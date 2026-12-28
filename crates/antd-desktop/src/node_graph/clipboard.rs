//! Instance-isolated graph clipboard (`Ctrl+C` / `Ctrl+V`) backed by `WidgetStore`.

use std::collections::{HashMap, HashSet};

use antd_primitives::store::WidgetStore;

use super::layout::find_non_overlapping_pos;
use super::model::{GraphDocument, GraphEdge, GraphNode, GraphSelection, GraphViewport};

pub(crate) const GRAPH_CLIPBOARD_KEY: &str = "__antd_node_graph_clipboard";

#[derive(Clone, Debug, Default)]
pub(crate) struct GraphClipboard {
    pub(crate) nodes: Vec<GraphNode>,
    pub(crate) edges: Vec<GraphEdge>,
    pub(crate) paste_count: usize,
}

/// Copies selected nodes (plus group descendants) and internal connecting edges to `WidgetStore`.
pub(crate) fn copy_selection_to_clipboard(
    store: &WidgetStore,
    doc: &GraphDocument,
    selection: &GraphSelection,
) -> bool {
    let sel_nodes = selection.selected_nodes();
    if sel_nodes.is_empty() {
        return false;
    }
    let copied_ids: HashSet<String> = doc
        .descendant_node_ids(&sel_nodes)
        .into_iter()
        .collect();
    let nodes: Vec<GraphNode> = doc
        .nodes
        .iter()
        .filter(|n| copied_ids.contains(&n.id) && !doc.is_node_effectively_hidden(&n.id))
        .cloned()
        .collect();
    if nodes.is_empty() {
        return false;
    }
    let node_id_set: HashSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    let edges: Vec<GraphEdge> = doc
        .edges
        .iter()
        .filter(|e| {
            node_id_set.contains(e.from_node.as_str())
                && node_id_set.contains(e.to_node.as_str())
        })
        .cloned()
        .collect();
    store.set(
        "",
        GRAPH_CLIPBOARD_KEY,
        GraphClipboard {
            nodes,
            edges,
            paste_count: 0,
        },
    );
    true
}

/// Pastes clipboard contents with remapped IDs at a non-overlapping offset, returning
/// `(next_doc, new_node_ids, new_edge_ids)`.
pub(crate) fn paste_from_clipboard(
    store: &WidgetStore,
    doc: &GraphDocument,
    vp: GraphViewport,
    canvas_size: [f32; 2],
    seq_start: &mut usize,
) -> Option<(GraphDocument, Vec<String>, Vec<String>)> {
    let mut clip = store.get::<GraphClipboard>("", GRAPH_CLIPBOARD_KEY)?;
    if clip.nodes.is_empty() {
        return None;
    }
    clip.paste_count += 1;
    let step = clip.paste_count as f32;
    store.set("", GRAPH_CLIPBOARD_KEY, clip.clone());

    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for n in &clip.nodes {
        let [nx, ny, nw, nh] = n.rect_world();
        min_x = min_x.min(nx);
        min_y = min_y.min(ny);
        max_x = max_x.max(nx + nw);
        max_y = max_y.max(ny + nh);
    }
    let (dx, dy) = if min_x.is_finite() {
        let bw = (max_x - min_x).max(140.0);
        let bh = (max_y - min_y).max(84.0);
        let dest = find_non_overlapping_pos(
            doc,
            vp,
            canvas_size,
            bw,
            bh,
            Some([min_x + 40.0 * step, min_y + 40.0 * step]),
        );
        (dest[0] - min_x, dest[1] - min_y)
    } else {
        (40.0 * step, 40.0 * step)
    };

    let mut id_map: HashMap<String, String> = HashMap::with_capacity(clip.nodes.len());
    let mut new_node_ids = Vec::with_capacity(clip.nodes.len());
    for n in &clip.nodes {
        let new_id = format!("paste-{}", *seq_start);
        *seq_start += 1;
        id_map.insert(n.id.clone(), new_id.clone());
        new_node_ids.push(new_id);
    }

    let mut next = doc.clone();
    for n in &clip.nodes {
        let mut c = n.clone();
        c.id = id_map[&n.id].clone();
        c.x += dx;
        c.y += dy;
        c.parent_id = n.parent_id.as_ref().and_then(|pid| id_map.get(pid).cloned());
        c.hidden = false;
        next.nodes.push(c);
    }

    let mut new_edge_ids = Vec::with_capacity(clip.edges.len());
    for e in &clip.edges {
        let (Some(fn_id), Some(tn_id)) = (id_map.get(&e.from_node), id_map.get(&e.to_node)) else {
            continue;
        };
        let mut ce = e.clone();
        let new_eid = format!("e-paste-{}", *seq_start);
        *seq_start += 1;
        ce.id = new_eid.clone();
        ce.from_node = fn_id.clone();
        ce.to_node = tn_id.clone();
        ce.waypoints = ce
            .waypoints
            .iter()
            .map(|p| [p[0] + dx, p[1] + dy])
            .collect();
        new_edge_ids.push(new_eid);
        next.edges.push(ce);
    }

    Some((next, new_node_ids, new_edge_ids))
}
