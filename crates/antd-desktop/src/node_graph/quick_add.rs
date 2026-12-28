//! Wire-drop quick-add node creation menu (`on_connect_end` parity).

use std::rc::Rc;

use antd_primitives::primitives::{MenuRow, MenuRowPalette};
use antd_primitives::store::WidgetStore;
use antd_primitives::theme_ext::AntThemeExt;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;
use rune::{
    Color, Cursor, El, StateAccess, TextStyle, Tx, TxHandler, col, el, row, text,
};

use super::canvas::{GraphDocumentChangeFn, NodeGraphUiState};
use super::chrome::ensure_aa;
use super::custom::flow_nopan;
use super::model::{
    GraphDocument, GraphEdge, GraphNode, GraphSelection, GraphViewport, MarkerType, NodeKind,
    NodePort, NodeStatus, PortDataType, PortDirection, snap_to_grid,
};
use crate::locale::NodeGraphLocale;

/// Node template listed inside the wire-drop Quick-Add menu.
#[derive(Clone, Debug)]
pub struct QuickAddItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: String,
    pub accent: Color,
    pub node_type: Option<String>,
    pub custom_body_height: Option<f32>,
    pub inputs: Vec<NodePort>,
    pub outputs: Vec<NodePort>,
    pub params: Vec<(String, String)>,
}

/// Payload emitted to `NodeGraph::on_connect_end` when a wire is dropped on empty canvas.
#[derive(Clone, Debug)]
pub struct ConnectEndEvent {
    pub anchor_node: String,
    pub anchor_port: String,
    pub anchor_dir: PortDirection,
    pub anchor_type: PortDataType,
    pub drop_screen: [f32; 2],
    pub drop_world: [f32; 2],
}

/// Optional callback invoked when a connection drag terminates on empty canvas.
pub type ConnectEndFn = Rc<dyn Fn(StateAccess<'_>, ConnectEndEvent, &mut Tx)>;

#[derive(Clone, Debug)]
pub(crate) struct QuickAddMenuState {
    pub(crate) screen_pos: [f32; 2],
    pub(crate) world_pos: [f32; 2],
    pub(crate) anchor_node: String,
    pub(crate) anchor_port: String,
    pub(crate) anchor_dir: PortDirection,
    pub(crate) anchor_type: PortDataType,
}

/// Built-in node templates covering all 8 [`PortDataType`]s for wire-drop creation.
pub fn default_quick_add_items(is_zh: bool) -> Vec<QuickAddItem> {
    vec![
        QuickAddItem {
            id: "qa-llm".into(),
            title: if is_zh { "推理节点" } else { "LLM Step" }.into(),
            subtitle: "Text -> Text/JSON".into(),
            category: "Model".into(),
            accent: hex(0x13C2C2),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("in", if is_zh { "输入" } else { "in" }, PortDataType::Text)],
            outputs: vec![
                NodePort::output("out", if is_zh { "文本" } else { "text" }, PortDataType::Text),
                NodePort::output("json", "json", PortDataType::Json),
            ],
            params: vec![("temperature".into(), "0.2".into())],
        },
        QuickAddItem {
            id: "qa-embed".into(),
            title: if is_zh { "向量化节点" } else { "Embedder" }.into(),
            subtitle: "Text -> Vector".into(),
            category: "Knowledge".into(),
            accent: hex(0x722ED1),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("q_in", if is_zh { "文本" } else { "text" }, PortDataType::Text)],
            outputs: vec![NodePort::output("vec", if is_zh { "向量" } else { "vec" }, PortDataType::Vector)],
            params: vec![("dim".into(), "1024".into())],
        },
        QuickAddItem {
            id: "qa-rerank".into(),
            title: if is_zh { "重排器" } else { "Reranker" }.into(),
            subtitle: "Vector -> Vector".into(),
            category: "Knowledge".into(),
            accent: hex(0x9254DE),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("v_in", if is_zh { "向量" } else { "chunks" }, PortDataType::Vector)],
            outputs: vec![NodePort::output("v_out", if is_zh { "精选" } else { "ranked" }, PortDataType::Vector)],
            params: vec![("top_n".into(), "4".into())],
        },
        QuickAddItem {
            id: "qa-tool".into(),
            title: if is_zh { "工具节点" } else { "JSON Tool" }.into(),
            subtitle: "JSON -> JSON".into(),
            category: "Action".into(),
            accent: hex(0xFA8C16),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("args", "args", PortDataType::Json)],
            outputs: vec![NodePort::output("res", "result", PortDataType::Json)],
            params: vec![("timeout_ms".into(), "3000".into())],
        },
        QuickAddItem {
            id: "qa-signal".into(),
            title: if is_zh { "信号处理" } else { "Signal Filter" }.into(),
            subtitle: "SIG -> SIG".into(),
            category: "Signal".into(),
            accent: hex(0xFA541C),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("sig_in", "in", PortDataType::Signal)],
            outputs: vec![NodePort::output("sig_out", "out", PortDataType::Signal)],
            params: vec![("gain".into(), "1.0".into())],
        },
        QuickAddItem {
            id: "qa-analog".into(),
            title: if is_zh { "PID 控制器" } else { "PID Block" }.into(),
            subtitle: "4-20mA -> CTRL".into(),
            category: "Control".into(),
            accent: hex(0x2F54EB),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("pv", "PV", PortDataType::Analog)],
            outputs: vec![
                NodePort::output("mv", "MV", PortDataType::Control),
                NodePort::output("pv_out", "PV", PortDataType::Analog),
            ],
            params: vec![("kp".into(), "2.0".into())],
        },
        QuickAddItem {
            id: "qa-ctrl".into(),
            title: if is_zh { "执行器" } else { "Actuator" }.into(),
            subtitle: "CTRL -> SIG/ALM".into(),
            category: "Actuator".into(),
            accent: hex(0x1677FF),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("cmd", "cmd", PortDataType::Control)],
            outputs: vec![
                NodePort::output("fb", "fb", PortDataType::Signal),
                NodePort::output("alm", "alm", PortDataType::Alarm),
            ],
            params: vec![("mode".into(), "auto".into())],
        },
        QuickAddItem {
            id: "qa-alarm".into(),
            title: if is_zh { "告警联锁" } else { "Alarm Gate" }.into(),
            subtitle: "ALM -> BOOL".into(),
            category: "Safety".into(),
            accent: hex(0xFF4D4F),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("trip", "trip", PortDataType::Alarm)],
            outputs: vec![NodePort::output("lock", "DO", PortDataType::Digital)],
            params: vec![("latch".into(), "true".into())],
        },
        QuickAddItem {
            id: "qa-bool".into(),
            title: if is_zh { "逻辑门" } else { "Logic Gate" }.into(),
            subtitle: "BOOL -> BOOL".into(),
            category: "Logic".into(),
            accent: hex(0x52C41A),
            node_type: None,
            custom_body_height: None,
            inputs: vec![NodePort::input("b_in", "in", PortDataType::Digital)],
            outputs: vec![NodePort::output("b_out", "out", PortDataType::Digital)],
            params: vec![("op".into(), "AND".into())],
        },
    ]
}

/// Filters templates compatible with the dragged wire endpoint, returning `(item, port_id)`.
pub(crate) fn filter_compatible_items(
    items: &[QuickAddItem],
    anchor_dir: PortDirection,
    anchor_type: PortDataType,
) -> Vec<(QuickAddItem, String)> {
    let want_dir = match anchor_dir {
        PortDirection::Output => PortDirection::Input,
        PortDirection::Input => PortDirection::Output,
    };
    let mut matches = Vec::new();
    for item in items {
        let ports = if want_dir == PortDirection::Input {
            &item.inputs
        } else {
            &item.outputs
        };
        if let Some(port) = ports.iter().find(|p| p.data_type.is_compatible_with(anchor_type)) {
            matches.push((item.clone(), port.id.clone()));
        }
    }
    if matches.is_empty() {
        let port_id = if want_dir == PortDirection::Input {
            "in"
        } else {
            "out"
        };
        let port = if want_dir == PortDirection::Input {
            NodePort::input(port_id, port_id, anchor_type)
        } else {
            NodePort::output(port_id, port_id, anchor_type)
        };
        let (inputs, outputs) = if want_dir == PortDirection::Input {
            (vec![port], vec![NodePort::output("out", "out", anchor_type)])
        } else {
            (vec![NodePort::input("in", "in", anchor_type)], vec![port])
        };
        matches.push((
            QuickAddItem {
                id: "qa-generic".into(),
                title: format!("{} Node", anchor_type.label()),
                subtitle: "Auto-matched".into(),
                category: "Custom".into(),
                accent: anchor_type.color(false),
                node_type: None,
                custom_body_height: None,
                inputs,
                outputs,
                params: Vec::new(),
            },
            port_id.to_owned(),
        ));
    }
    matches
}

/// Renders the `1.0x` floating Quick-Add panel at the wire-drop location with dismiss scrim.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_quick_add_menu(
    graph_key: &str,
    theme: &AntTheme,
    loc: &NodeGraphLocale,
    panel_bg: Color,
    cw: f32,
    ch: f32,
    doc: &Rc<GraphDocument>,
    vp: GraphViewport,
    menu: &QuickAddMenuState,
    items: &[QuickAddItem],
    is_ctrl: bool,
    on_change: Option<&GraphDocumentChangeFn>,
    store: &WidgetStore,
    scope: &str,
) -> El {
    let dark = theme.dark;
    let compatible = filter_compatible_items(items, menu.anchor_dir, menu.anchor_type);
    const MENU_W: f32 = 212.0;
    let menu_h_est = (34.0 + compatible.len() as f32 * 32.0).min(260.0);
    let mx = menu.screen_pos[0].clamp(8.0, (cw - MENU_W - 8.0).max(8.0));
    let my = menu.screen_pos[1].clamp(8.0, (ch - menu_h_est - 8.0).max(8.0));

    let (st_scrim, sc_scrim, k_scrim) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let backdrop = el()
        .key(format!("{graph_key}/quick-add-backdrop"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .on_background_press(TxHandler::from_erased(move |_, tx| {
            st_scrim.update(&sc_scrim, &k_scrim, NodeGraphUiState::default, |u| {
                u.quick_add_menu = None;
            });
            tx.instant();
        }));

    let mut card = col()
        .key(format!("{graph_key}/quick-add-menu"))
        .role("menu")
        .label(loc.quick_add_title.clone())
        .pin(Some(mx), Some(my), None, None)
        .w(MENU_W)
        .padding(6.0)
        .gap(3.0)
        .radius(theme.border_radius)
        .fill(panel_bg)
        .border(1.0, theme.color_border)
        .child(
            row()
                .w_full()
                .px(6.0)
                .h(22.0)
                .justify_between()
                .center_y()
                .child(
                    text(loc.quick_add_title.clone())
                        .font(TextStyle::new(11.0, 600.0).lh(14.0))
                        .color(ensure_aa(theme.color_text_secondary, panel_bg, dark)),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            el().size(6.0, 6.0)
                                .radius(3.0)
                                .fill(menu.anchor_type.color(dark)),
                        )
                        .child(
                            text(menu.anchor_type.label())
                                .font(TextStyle::new(9.5, 600.0).mono().lh(12.0))
                                .color(ensure_aa(menu.anchor_type.color(dark), panel_bg, dark)),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.color_split));

    for (item, match_port_id) in compatible {
        let (st_i, sc_i, k_i) = (store.clone(), scope.to_owned(), graph_key.to_owned());
        let doc_i = Rc::clone(doc);
        let menu_i = menu.clone();
        let cb_i = on_change.cloned();
        let item_key = format!("{graph_key}/quick-add-item-{}", item.id);
        let item_title = item.title.clone();
        let item_sub = item.subtitle.clone();
        let item_accent = item.accent;
        let pal = MenuRowPalette {
            active_bg: theme.color_bg_text_hover,
            ..MenuRowPalette::option(theme, false, false)
        };
        let row_el = MenuRow::new(item_key, pal)
            .role("menuitem")
            .label(item_title.clone())
            .height(30.0)
            .px(8.0)
            .gap(7.0)
            .radius(theme.border_radius_xs)
            .focusable(true)
            .press_on_return(true)
            .child(
                el().size(7.0, 7.0)
                    .radius(3.5)
                    .fill(item_accent)
                    .shrink_by(0.0),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text(item_title)
                            .font(TextStyle::new(11.5, 600.0).lh(14.0))
                            .color(ensure_aa(theme.color_text, panel_bg, dark))
                            .truncate(),
                    )
                    .child(
                        text(item_sub)
                            .font(TextStyle::new(9.5, 400.0).lh(11.0))
                            .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark))
                            .truncate(),
                    ),
            )
            .build(theme)
            .on_press(TxHandler::from_erased(move |sa, tx| {
                let mut seq = 1usize;
                st_i.update(&sc_i, &k_i, NodeGraphUiState::default, |u| {
                    seq = u.next_node_seq;
                    u.next_node_seq += 2;
                });
                let nid = format!("qa-node-{seq}");
                let eid = format!("qa-edge-{}", seq + 1);
                let nx = snap_to_grid(menu_i.world_pos[0], vp.snap_grid, vp.grid_size);
                let ny = snap_to_grid(menu_i.world_pos[1] - 42.0, vp.snap_grid, vp.grid_size);
                let mut next = (*doc_i).clone();
                next.nodes.push(GraphNode {
                    id: nid.clone(),
                    title: item.title.clone(),
                    subtitle: item.subtitle.clone(),
                    category: item.category.clone(),
                    accent: item.accent,
                    status: NodeStatus::Idle,
                    x: nx,
                    y: ny,
                    inputs: item.inputs.clone(),
                    outputs: item.outputs.clone(),
                    params: item.params.clone(),
                    kind: NodeKind::Standard,
                    node_type: item.node_type.clone(),
                    custom_body_height: item.custom_body_height,
                    ..GraphNode::default()
                });
                let (fn_n, fp_p, tn_n, tp_p) = if menu_i.anchor_dir == PortDirection::Output {
                    (
                        menu_i.anchor_node.clone(),
                        menu_i.anchor_port.clone(),
                        nid.clone(),
                        match_port_id.clone(),
                    )
                } else {
                    (
                        nid.clone(),
                        match_port_id.clone(),
                        menu_i.anchor_node.clone(),
                        menu_i.anchor_port.clone(),
                    )
                };
                next.edges.push(GraphEdge {
                    id: eid,
                    from_node: fn_n,
                    from_port: fp_p,
                    to_node: tn_n,
                    to_port: tp_p,
                    label: menu_i.anchor_type.label().to_lowercase(),
                    data_type: menu_i.anchor_type,
                    marker_end: MarkerType::ArrowClosed,
                    ..GraphEdge::default()
                });
                let next_rc = Rc::new(next.clone());
                st_i.update(&sc_i, &k_i, NodeGraphUiState::default, |u| {
                    let prev_sel = u.selection.clone();
                    u.history.push_rc_with_selection(Rc::clone(&doc_i), prev_sel);
                    if !is_ctrl {
                        u.doc = Some(next_rc);
                    }
                    u.selection = GraphSelection::Node(nid);
                    u.quick_add_menu = None;
                });
                if let Some(f) = &cb_i {
                    f(sa, next, tx);
                } else {
                    tx.instant();
                }
            }));
        card = card.child(row_el);
    }

    let card = flow_nopan(theme.apply_shadow(card, &theme.box_shadow_secondary));
    el().key(format!("{graph_key}/quick-add-layer"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .cursor(Cursor::Default)
        .child(backdrop)
        .child(card)
}
